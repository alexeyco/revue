# Security Policy

## Reporting a vulnerability

Report it privately through GitHub: the repository's **Security** tab → **Report
a vulnerability**. Please don't open a public issue, and don't disclose it until
it's fixed.

Include the affected version, your platform, the steps to reproduce it, and what
an attacker could do. If an AI tool found it, say so, and confirm it yourself
first.

You'll get a reply as soon as possible, and updates until it's fixed.

## Supported versions

The latest version on `master`. Update it before reporting.

## Scope

These are of particular interest:

- **Shell commands.** Anything that lets input from files, Git, web addresses or
  other untrusted sources run as a command is high severity.
- **Secrets.** Anything that exposes an API key or a login token counts.
- **Files the program writes.** A write outside what it says it writes counts.

Out of scope: anything that already needs code running on your machine.
