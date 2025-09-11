use anyhow::Result;
use fltk::{
    app, button::Button, prelude::*, window::Window,
    frame::Frame, group::Flex, input::{Input, IntInput}, output::MultilineOutput, menu::Choice,
};
use glob::glob;
use image::{RgbaImage, GenericImageView};
use librashader::presets::{ShaderFeatures, ShaderPreset, WildcardContext};
use librashader::runtime::wgpu::{FilterChain, FilterChainOptions, WgpuOutputView};
use librashader::runtime::{Size, Viewport};
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread;
use wgpu::util::DeviceExt;

enum AppMessage {
    Log(String),
    ProcessingDone,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Axis {
    XY,
    XZ,
    YZ,
}

fn main() -> Result<()> {
    let app = app::App::default();
    let mut wind = Window::new(100, 100, 800, 600, "Librashader Stack Processor");
    let mut flex = Flex::default().with_size(780, 580).center_of_parent().column();

    let mut grid = fltk::group::Flex::default().row();
    grid.set_pad(10);
    let input_label = Frame::default().with_label("Input Directory:");
    let input_field = Input::default();
    let mut input_button = Button::default().with_label("Select...");
    grid.fixed(&input_label, 120);
    grid.fixed(&input_button, 80);
    grid.end();

    let mut grid2 = fltk::group::Flex::default().row();
    grid2.set_pad(10);
    let output_label = Frame::default().with_label("Output Directory:");
    let output_field = Input::default();
    let mut output_button = Button::default().with_label("Select...");
    grid2.fixed(&output_label, 120);
    grid2.fixed(&output_button, 80);
    grid2.end();

    let mut grid3 = fltk::group::Flex::default().row();
    grid3.set_pad(10);
    let preset_label = Frame::default().with_label("Shader Preset:");
    let preset_field = Input::default();
    let mut preset_button = Button::default().with_label("Select...");
    grid3.fixed(&preset_label, 120);
    grid3.fixed(&preset_button, 80);
    grid3.end();

    let mut grid4 = fltk::group::Flex::default().row();
    grid4.set_pad(10);
    let history_label = Frame::default().with_label("History Length:");
    let mut history_input = IntInput::default();
    history_input.set_value("1");
    let axis_label = Frame::default().with_label("Axis:");
    let mut axis_choice = Choice::default();
    axis_choice.add_choice("XY|XZ|YZ");
    axis_choice.set_value(0);
    grid4.fixed(&history_label, 120);
    grid4.fixed(&history_input, 80);
    grid4.fixed(&axis_label, 80);
    grid4.end();


    let mut run_button = Button::default().with_label("Run Processing");
    let mut log_output = MultilineOutput::default();

    flex.fixed(&grid, 30);
    flex.fixed(&grid2, 30);
    flex.fixed(&grid3, 30);
    flex.fixed(&grid4, 30);
    flex.fixed(&run_button, 40);

    flex.end();
    wind.end();
    wind.show();

    let (tx, rx) = mpsc::channel::<AppMessage>();

    input_button.set_callback({
        let mut input_field = input_field.clone();
        move |_| {
            if let Some(path) = fltk::dialog::dir_chooser("Select Input Directory", "", false) {
                input_field.set_value(&path);
            }
        }
    });

    output_button.set_callback({
        let mut output_field = output_field.clone();
        move |_| {
            if let Some(path) = fltk::dialog::dir_chooser("Select Output Directory", "", false) {
                output_field.set_value(&path);
            }
        }
    });

    preset_button.set_callback({
        let mut preset_field = preset_field.clone();
        move |_| {
            if let Some(path) = fltk::dialog::file_chooser("Select Shader Preset", "*.slangp", ".", false) {
                preset_field.set_value(&path);
            }
        }
    });

    run_button.set_callback({
        let tx = tx.clone();
        let mut log_output_clone = log_output.clone();
        move |_| {
            log_output_clone.set_value("");
            tx.send(AppMessage::Log("Starting processing...".to_string())).unwrap();
            let input_dir = PathBuf::from(input_field.value());
            let output_dir = PathBuf::from(output_field.value());
            let preset = PathBuf::from(preset_field.value());
            let history_len = history_input.value().parse().unwrap_or(0);
            let axis = match axis_choice.value() {
                0 => Axis::XY,
                1 => Axis::XZ,
                2 => Axis::YZ,
                _ => Axis::XY,
            };

            let tx_clone = tx.clone();
            thread::spawn(move || {
                if let Err(e) = run_processing(input_dir, output_dir, preset, history_len, axis, tx_clone.clone()) {
                    tx_clone.send(AppMessage::Log(format!("Error: {}", e))).unwrap();
                }
                tx_clone.send(AppMessage::ProcessingDone).unwrap();
            });
        }
    });

    while app.wait() {
        if let Ok(msg) = rx.try_recv() {
            match msg {
                AppMessage::Log(line) => {
                    let mut text = log_output.value();
                    text.push_str(&line);
                    text.push('\n');
                    log_output.set_value(&text);
                    app::awake();
                }
                AppMessage::ProcessingDone => {
                    let mut text = log_output.value();
                    text.push_str("Processing finished.\n");
                    log_output.set_value(&text);
                    app::awake();
                }
            }
        }
    }

    Ok(())
}


fn run_processing(input_dir: PathBuf, output_dir: PathBuf, preset_path: PathBuf, history_len: usize, axis: Axis, tx: Sender<AppMessage>) -> Result<()> {
    tx.send(AppMessage::Log(format!("Axis: {:?}, History: {}", axis, history_len)))?;
    std::fs::create_dir_all(&output_dir)?;

    let mut image_paths: Vec<PathBuf> = glob(&format!("{}/*.png", input_dir.display()))?
        .filter_map(Result::ok)
        .collect();
    image_paths.sort();

    if image_paths.is_empty() {
        tx.send(AppMessage::Log("No PNG images found in the input directory.".to_string()))?;
        return Ok(());
    }

    tx.send(AppMessage::Log(format!("Found {} images to process.", image_paths.len())))?;

    let (device, queue) = pollster::block_on(async {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await?;

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("processing device"),
                    ..Default::default()
                },
                None,
            )
            .await?;
        Ok::<_, anyhow::Error>((device, queue))
    })?;

    let context = WildcardContext::new();
    let preset =
        ShaderPreset::try_parse_with_context(preset_path, ShaderFeatures::NONE, context)?;

    let options = FilterChainOptions {
        ..Default::default()
    };

    let mut filter_chain = FilterChain::load_from_preset(preset, &device, &queue, Some(&options))?;

    for (i, path) in image_paths.iter().enumerate() {
        tx.send(AppMessage::Log(format!("Processing image {}/{}: {}", i + 1, image_paths.len(), path.display())))?;

        let img = image::open(path)?.to_rgba8();
        let (width, height) = img.dimensions();
        let image_size = Size::new(width, height);

        let input_texture = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("Input Texture"),
                size: image_size.into(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &img.into_raw(),
        );

        let output_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Output Texture"),
            size: image_size.into(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });

        let output_view = output_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let wgpu_output_view = WgpuOutputView::new_from_raw(
            &output_view,
            image_size,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        let viewport = Viewport::new_render_target_sized_origin(wgpu_output_view, None)?;

        let mut cmd =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Processing Commands") });

        filter_chain.frame(&input_texture, &viewport, &mut cmd, i, None)?;

        let buffer_dimensions = BufferDimensions::new(width as usize, height as usize);
        let output_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Output Buffer"),
            size: (buffer_dimensions.padded_bytes_per_row * buffer_dimensions.height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        cmd.copy_texture_to_buffer(
            output_texture.as_image_copy(),
            wgpu::ImageCopyBuffer {
                buffer: &output_buffer,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(buffer_dimensions.padded_bytes_per_row as u32),
                    rows_per_image: Some(height),
                },
            },
            image_size.into(),
        );

        queue.submit(Some(cmd.finish()));

        let buffer_slice = output_buffer.slice(..);
        let (tx_map, rx_map) = mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
            tx_map.send(result).unwrap();
        });

        let _ = device.poll(wgpu::PollType::Wait);

        rx_map.recv()??;

        let pixels = {
            let data = buffer_slice.get_mapped_range();
            let mut pixels = Vec::with_capacity(buffer_dimensions.unpadded_bytes_per_row * buffer_dimensions.height);
            for chunk in data.chunks(buffer_dimensions.padded_bytes_per_row) {
                pixels.extend_from_slice(&chunk[..buffer_dimensions.unpadded_bytes_per_row]);
            }
            pixels
        };

        output_buffer.unmap();

        let output_image = RgbaImage::from_raw(width, height, pixels)
            .ok_or_else(|| anyhow::anyhow!("Failed to create output image from raw data"))?;

        let out_path = output_dir.join(path.file_name().unwrap());
        output_image.save(out_path)?;
    }

    Ok(())
}

struct BufferDimensions {
    height: usize,
    unpadded_bytes_per_row: usize,
    padded_bytes_per_row: usize,
}

impl BufferDimensions {
    fn new(width: usize, height: usize) -> Self {
        let bytes_per_pixel = 4; // RGBA8
        let unpadded_bytes_per_row = width * bytes_per_pixel;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
        let padded_bytes_per_row_padding = (align - unpadded_bytes_per_row % align) % align;
        let padded_bytes_per_row = unpadded_bytes_per_row + padded_bytes_per_row_padding;
        Self {
            height,
            unpadded_bytes_per_row,
            padded_bytes_per_row,
        }
    }
}
