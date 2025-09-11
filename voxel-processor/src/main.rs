use clap::{Parser, ValueEnum};
use std::path::{Path, PathBuf};
use anyhow::{Result, anyhow};
use image::{RgbaImage};
use librashader::presets::{ShaderFeatures, ShaderPreset};
use librashader_test::render::{RenderTest};
use librashader_runtime::parameters::RuntimeParameters;
use librashader::{FastHashMap, ShortString};

/// A simple application to process a stack of images with a shader.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Path to the directory containing the input images.
    #[arg(short, long)]
    input_dir: PathBuf,

    /// Path to the directory where the output images will be saved.
    #[arg(short, long)]
    output_dir: PathBuf,

    /// Path to the shader preset file (.slangp).
    #[arg(short, long)]
    shader: PathBuf,

    /// The runtime to use to render the shader preset.
    #[arg(value_enum, short, long)]
    runtime: Runtime,

    /// Parameters to pass to the shader preset, comma separated with equals signs.
    ///
    /// For example, crt_gamma=2.5,halation_weight=0.001
    #[arg(long, value_delimiter = ',', num_args = 1..)]
    params: Option<Vec<String>>,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
enum Runtime {
    #[cfg(feature = "wgpu")]
    #[clap(name = "wgpu")]
    Wgpu,
}

macro_rules! get_runtime {
    ($rt:ident, $image:ident) => {
        match $rt {
            #[cfg(feature = "wgpu")]
            Runtime::Wgpu => Box::new(librashader_test::render::wgpu::Wgpu::new($image.as_path())?),
        }
    };
}

fn main() -> Result<()> {
    let args = Args::parse();

    println!("Input directory: {}", args.input_dir.display());
    println!("Output directory: {}", args.output_dir.display());
    println!("Shader path: {}", args.shader.display());

    // Create the output directory if it doesn't exist.
    if !args.output_dir.exists() {
        std::fs::create_dir_all(&args.output_dir)?;
    }

    process_image_stack(&args.input_dir, &args.output_dir, &args.shader, args.runtime, args.params)?;

    Ok(())
}

fn process_image_stack(input_dir: &Path, output_dir: &Path, shader_path: &Path, runtime: Runtime, params: Option<Vec<String>>) -> Result<()> {
    println!("Loading image stack from: {}", input_dir.display());

    let mut paths: Vec<_> = std::fs::read_dir(input_dir)?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.path().extension().map_or(false, |ext| ext == "png")
        })
        .map(|entry| entry.path())
        .collect();

    paths.sort();

    if paths.is_empty() {
        println!("No PNG files found in input directory.");
        return Ok(());
    }

    let preset = ShaderPreset::try_parse(shader_path, ShaderFeatures::NONE)?;
    let params = parse_params(params)?;

    for (i, path) in paths.iter().enumerate() {
        println!("Processing image: {}", path.display());

        // Re-initialize the runtime for each image.
        let mut test_harness: Box<dyn RenderTest> = get_runtime!(runtime, path);

        let output_image: RgbaImage = test_harness.render_with_preset_and_params(
            preset.clone(),
            i, // Use the frame index for history
            None,
            Some(&|rp| set_params(rp, &params)),
            None,
        )?;

        let output_path = output_dir.join(path.file_name().unwrap());
        output_image.save(&output_path)?;
        println!("Saved processed image to: {}", output_path.display());
    }

    Ok(())
}

fn parse_params(
    assignments: Option<Vec<String>>,
) -> Result<Option<FastHashMap<ShortString, f32>>> {
    let Some(assignments) = assignments else {
        return Ok(None);
    };

    let mut map = FastHashMap::default();
    for string in assignments {
        let Some((left, right)) = string.split_once("=") else {
            return Err(anyhow!("Encountered invalid parameter string {string}"));
        };

        let value = right
            .parse::<f32>()
            .map_err(|_| anyhow!("Encountered invalid parameter value: {right}"))?;

        map.insert(ShortString::from(left), value);
    }

    Ok(Some(map))
}

fn set_params(
    params: &RuntimeParameters,
    assignments: &Option<FastHashMap<ShortString, f32>>,
) {
    let Some(assignments) = assignments else {
        return;
    };

    params.update_parameters(|params| {
        for (key, param) in assignments {
            params.insert(key.clone(), *param);
        }
    });
}
