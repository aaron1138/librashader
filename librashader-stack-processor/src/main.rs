use anyhow::Result;
use clap::{Parser, ValueEnum};
use glob::glob;
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(ValueEnum, Clone, Debug, Default)]
enum Axis {
    #[default]
    XY,
    XZ,
    YZ,
}

/// A modular program for applying RetroArch style and compatible shaders to stacks of PNG images.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    /// The path to the directory containing the input PNG slices.
    #[arg(short, long)]
    input_dir: PathBuf,

    /// The path to the directory where the output PNG slices will be saved.
    #[arg(short, long)]
    output_dir: PathBuf,

    /// The path to the shader preset to load. (Currently unused)
    #[arg(short, long)]
    preset: Option<PathBuf>,

    /// The number of previous frames to use as history for multi-pass effects.
    #[arg(long, default_value_t = 0)]
    history_len: usize,

    /// The axis to process.
    #[arg(long, value_enum, default_value_t = Axis::XY)]
    axis: Axis,
}

fn main() -> Result<()> {
    let args = Args::parse();

    std::fs::create_dir_all(&args.output_dir)?;

    println!("Processing axis: {:?}", args.axis);

    // The rest of the logic is for the XY axis for now.
    // In the future, XZ and YZ processing would involve loading the full stack
    // into a 3D volume and then re-slicing it along the specified axis before this loop.

    let mut image_paths: Vec<PathBuf> = glob(&format!("{}/*.png", args.input_dir.display()))?
        .filter_map(Result::ok)
        .collect();
    image_paths.sort();

    if image_paths.is_empty() {
        println!("No PNG images found in the input directory.");
        return Ok(());
    }

    println!(
        "Found {} images to process with a history length of {}.",
        image_paths.len(),
        args.history_len
    );

    // A double-ended queue to hold the paths of the last N processed images.
    let mut history: VecDeque<&Path> = VecDeque::with_capacity(args.history_len);

    for (i, path) in image_paths.iter().enumerate() {
        let file_name = path.file_name().unwrap();
        let out_path = args.output_dir.join(file_name);

        println!(
            "Processing image {}/{}: {}",
            i + 1,
            image_paths.len(),
            path.display()
        );

        // Simulate passing history to the processing function.
        let history_paths: Vec<&Path> = history.iter().copied().collect();
        if !history_paths.is_empty() {
            println!("  With history:");
            for (j, history_path) in history_paths.iter().enumerate() {
                println!("    - History {}: {}", j, history_path.display());
            }
        } else if args.history_len > 0 {
            println!("  With history: (no history yet for this frame)");
        }

        // Stubbed processing: Just copy the file for now.
        fs::copy(path, &out_path)?;

        // Update the history buffer
        if args.history_len > 0 {
            if history.len() == args.history_len {
                history.pop_front(); // Remove the oldest frame
            }
            history.push_back(path); // Add the current frame
        }
    }

    println!("All images processed successfully.");

    Ok(())
}
