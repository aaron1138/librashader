#!/bin/bash

# This script builds the necessary components for the slice processor.
# It first builds the Rust-based librashader-cli tool, then builds the C++ wrapper application.

set -e # Exit immediately if a command exits with a non-zero status.

echo "--- Building librashader-cli ---"

# The Cargo.toml for librashader-cli needs to be temporarily modified
# to add features required for building on a stable Rust toolchain.
CLI_CARGO_TOML="librashader-cli/Cargo.toml"
CLI_CARGO_TOML_BACKUP="librashader-cli/Cargo.toml.bak"

# Backup the original file
cp "$CLI_CARGO_TOML" "$CLI_CARGO_TOML_BACKUP"

# Modify the file. This is fragile but necessary in this environment.
# We are adding "stable" and "reflect-cross" to the librashader dependency features.
sed -i 's/features = \["presets", "preprocess", "serde"\]/features = \["presets", "preprocess", "serde", "stable", "reflect-cross"\]/' "$CLI_CARGO_TOML"

echo "Temporarily modified $CLI_CARGO_TOML to add 'stable' and 'reflect-cross' features."

# Build the CLI tool
cargo build -p librashader-cli --no-default-features --features wgpu --release

# Restore the original Cargo.toml
mv "$CLI_CARGO_TOML_BACKUP" "$CLI_CARGO_TOML"
echo "Restored original $CLI_CARGO_TOML."

echo "--- Building slice-processor C++ wrapper ---"

# Create a build directory if it doesn't exist
mkdir -p slice-processor/build
cd slice-processor/build

# Configure and build the C++ application
cmake ..
make

echo ""
echo "--- Build Complete ---"
echo "librashader-cli executable is at: $(pwd)/../../target/release/librashader-cli"
echo "slice-processor executable is at:  $(pwd)/slice-processor"
echo ""
echo "To run:"
echo "./slice-processor/build/slice-processor ./target/release/librashader-cli <input_dir> <output_dir> <shader.slangp>"
