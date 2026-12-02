//! Lexer benchmarks: markdown and rust highlighting over ~780 lines, the
//! workload the design notes quote. Run with `cargo bench`.

use criterion::{Criterion, criterion_group, criterion_main};
use revue::adapters::syntax::SyntaxAdapter;
use revue::core::application::ports::SyntaxPort;

fn lexer(c: &mut Criterion) {
    let syntax = SyntaxAdapter::new();
    let block = "# Title\n\nSome **bold** and `code` and [link](http://x).\n\n- item one\n- item two\n\n```rust\nfn main() { let x = 1; }\n```\n\n> quote\n\n";
    let md_text = block.repeat(60);
    let md: Vec<&str> = md_text.lines().collect();
    let rs_text = "fn main() { let x = \"hi\"; println!(\"{}\", x); }\n".repeat(md.len());
    let rs: Vec<&str> = rs_text.lines().collect();

    c.bench_function("lexer markdown 780 lines", |b| {
        b.iter(|| syntax.highlight("a.md", &md))
    });
    c.bench_function("lexer rust 780 lines", |b| {
        b.iter(|| syntax.highlight("a.rs", &rs))
    });
}

criterion_group!(benches, lexer);
criterion_main!(benches);
