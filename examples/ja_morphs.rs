//! Prints the IPADIC analysis of each argument, for writing morpheme rules.
fn main() -> Result<(), String> {
    let linter = fumint::ja::Linter::new()?;
    for text in std::env::args().skip(1) {
        println!("# {text}");
        for m in linter.analyze(&text)? {
            println!(
                "{}\t{},{}\t{}\t{}\t{}",
                m.surface, m.pos, m.pos1, m.ctype, m.cform, m.base
            );
        }
    }
    Ok(())
}
