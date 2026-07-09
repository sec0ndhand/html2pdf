use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "pdf2html", version, about = "Convert HTML/CSS to PDF")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    /// Convert an HTML file to PDF
    Convert {
        /// Input HTML file path
        input: PathBuf,
        /// Output PDF file path
        #[arg(short, long)]
        output: PathBuf,
        /// Additional font directory (may be repeated)
        #[arg(long = "font-dir")]
        font_dirs: Vec<PathBuf>,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Convert {
            input,
            output,
            font_dirs,
        } => {
            let html = std::fs::read_to_string(&input)?;
            let options = pdf2html::ConvertOptions {
                font_dirs,
                ..Default::default()
            };
            let pdf_bytes = pdf2html::convert_html_to_pdf(&html, options)?;
            std::fs::write(&output, &pdf_bytes)?;
            eprintln!("Written {} bytes to {}", pdf_bytes.len(), output.display());
        }
    }
    Ok(())
}
