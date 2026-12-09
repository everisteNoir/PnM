//! `cargo run -p pnm-import --example report -- path/to/geogebra.xml` prints an import report.
use pnm_import::{geogebra, Severity};

fn main() {
    for path in std::env::args().skip(1) {
        let xml = std::fs::read_to_string(&path).expect("readable file");
        match geogebra::import(&xml, Some(&path)) {
            Ok(done) => {
                let r = &done.report;
                println!(
                    "{path}: {} of {} objects imported, {} skipped",
                    r.imported, r.total, r.skipped
                );
                for d in r
                    .diagnostics
                    .iter()
                    .filter(|d| d.severity != Severity::Info)
                {
                    println!(
                        "    {:?} {} {}",
                        d.severity,
                        d.label.as_deref().unwrap_or("-"),
                        d.message
                    );
                }
            }
            Err(error) => println!("{path}: {error}"),
        }
    }
}
