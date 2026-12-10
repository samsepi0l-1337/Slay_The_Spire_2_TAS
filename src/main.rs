fn main() -> anyhow::Result<()> {
    println!("{}", sts2_tas::cli::run(std::env::args().collect())?);
    Ok(())
}
