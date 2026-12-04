-- revue.lua — Rex glue for the revue review plugin.
--
-- Loaded by one dofile line in ~/.config/rex/init.lua:
--   dofile("<install-dir>/lua/revue.lua")
-- Behavior contract: docs/spec/. Validates the agent, opens a tab, and the
-- tab runs the wrapper which launches the TUI and delivers the annotations.
--
-- Every Rex call below uses a verified form (see docs/design.md). Terminal
-- methods are called via rex.call("block.method", ...) with an EXPLICIT
-- block_id = ctx.block_id: rex.block.call would auto-fill the server's active
-- block, which can differ from the app-focused block the hotkey applies to.

local AGENTS = { opencode = true, claude = true, codex = true }

-- The queued session.select fires only after run returns, while the app may
-- still be learning about a just-created window from its event stream. Give
-- the event this many seconds of head start (see the queue call below).
local FOCUS_HEAD_START = 0.3

-- Relocatable: resolve paths relative to this file (lua/), so the plugin works
-- from the repo or any install directory. At server boot dofile reports the
-- source as "@/abs/path.lua"; a config reload reports "/abs/path.lua" without
-- the "@" — strip the prefix when present, never the leading slash.
local here = debug.getinfo(1, "S").source:gsub("^@", "")
local dir = here:match("(.*/)") or "./"
local WRAPPER = dir .. "../wrapper/revue-run.sh"

-- origin block_id -> review block_id. In memory; a server restart forgets it.
local reviews = {}

-- Call a terminal method on an explicit block (not the server's active one).
local function terminal_method(session_id, block_id, method)
  return rex.call("block.method", {
    session_id = session_id,
    block_id = block_id,
    method = method,
    args = {},
  })
end

-- Return the agent app name in the origin block, or nil.
-- program_status is primary; the foreground process name is the fallback.
local function detect_agent(session_id, block_id)
  local status = terminal_method(session_id, block_id, "program_status")
  if status and status.records then
    for _, rec in ipairs(status.records) do
      if AGENTS[rec.app] then
        return rec.app
      end
    end
  end
  local proc = terminal_method(session_id, block_id, "process")
  if proc and proc.foreground and AGENTS[proc.foreground.name] then
    return proc.foreground.name
  end
  return nil
end

-- Return the origin block's live cwd, or nil.
local function block_cwd(session_id, block_id)
  local proc = terminal_method(session_id, block_id, "process")
  if proc and proc.foreground then
    return proc.foreground.cwd
  end
  return nil
end

-- True when the review block recorded for this origin is still alive.
local function review_alive(entry)
  if not entry then
    return false
  end
  local info = rex.session.describe_block { block_id = entry.block }
  return info ~= nil
end

local function run(ctx, args)
  local origin = ctx.block_id
  if not origin then
    error("revue: no focused block to review", 0)
  end

  -- Already reviewing this origin? Show the existing tab.
  local existing = reviews[origin]
  if review_alive(existing) then
    rex.client.queue("session.select", {
      session_id = ctx.session_id,
      window_id = existing.window,
    })
    return
  end

  if not detect_agent(ctx.session_id, origin) then
    error("No agent in this tab", 0)
  end

  local cwd = block_cwd(ctx.session_id, origin)
  if not cwd then
    error("revue: could not read the tab's working directory", 0)
  end

  local r, err = rex.exec({ "git", "rev-parse", "--show-toplevel" }, { cwd = cwd, timeout = 10 })
  if r == nil then
    error("Git could not run: " .. tostring(err), 0)
  end
  if not r.ok then
    error("Not a git repository", 0)
  end

  -- Open the review tab. The origin is baked into the command's environment so
  -- the delivery address is fixed for this tab's lifetime (no focus collision).
  local cmd = string.format(
    "REVUE_ORIGIN_SESSION=%s REVUE_ORIGIN_BLOCK=%s %s",
    ctx.session_id, origin, WRAPPER)
  local w, werr = rex.session.new_window {
    window_label = "revue",
    layout = rex.layout.block {
      flavor = "com.superlogical.terminal.shell",
      options = {
        command = { "sh", "-c", cmd },
        cwd = cwd,
        exit = { on_completion = true },
      },
    },
  }
  if w == nil then
    error("revue: could not open the review tab: " .. tostring(werr), 0)
  end

  reviews[origin] = { block = w.block_ids[1], window = w.window_id }

  -- The app's displayed tab follows client actions, not server focus. Ask the
  -- app to show the new review tab. From a hotkey action this needs no Remote
  -- Control: RC gates actions from the CLI only (see customize/actions.md).
  --
  -- Queued client actions run only after run returns, so a select fired
  -- immediately can race the app's window-creation event and leave the tab
  -- unfocused (intermittent). Config actions have no rex.sleep, so wait on a
  -- sleeping subprocess — rex.exec yields while it runs — to let the creation
  -- event land first.
  local ok, _ = rex.exec({"sleep", tostring(FOCUS_HEAD_START)}, { timeout = 5 })
  if not ok then
    rex.log("revue: focus head-start wait failed; queueing select anyway")
  end
  rex.client.queue("session.select", {
    session_id = ctx.session_id,
    window_id = w.window_id,
  })
end

local M = {}

function M.setup(opts)
  rex.action {
    name = "revue",
    title = "Revue: review in a tab",
    run = run,
  }

  rex.bind((opts and opts.key) or "cmd+shift+r", "revue")
end

if ... == nil then
  M.setup()
end

return M
