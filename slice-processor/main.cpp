#include <iostream>
#include <vector>
#include <string>
#include <filesystem>
#include <algorithm>
#include <regex>
#include <cstdlib> // For std::system

// --- File Handling ---

int extractNumber(const std::string& filename) {
    std::regex re("(\\d+)(?!.*\\d)");
    std::smatch match;
    if (std::regex_search(filename, match, re) && match.size() > 1) {
        return std::stoi(match.str(1));
    }
    return 0;
}

void getSortedImageStack(const std::string& directoryPath, std::vector<std::filesystem::path>& files) {
    files.clear();
    if (!std::filesystem::exists(directoryPath) || !std::filesystem::is_directory(directoryPath)) {
        std::cerr << "Error: Directory does not exist or is not a directory: " << directoryPath << std::endl;
        return;
    }
    for (const auto& entry : std::filesystem::directory_iterator(directoryPath)) {
        if (entry.is_regular_file() && entry.path().extension() == ".png") {
            files.push_back(entry.path());
        }
    }
    std::sort(files.begin(), files.end(), [](const std::filesystem::path& a, const std::filesystem::path& b) {
        return extractNumber(a.filename().string()) < extractNumber(b.filename().string());
    });
}

// --- Core Processor ---

class Processor {
public:
    Processor(const std::string& cliPath) : m_cliPath(cliPath) {
        // Check if the CLI tool exists at the expected path.
        if (!std::filesystem::exists(m_cliPath)) {
            std::cerr << "FATAL: librashader-cli not found at " << m_cliPath << std::endl;
            m_initialized = false;
        } else {
             m_initialized = true;
        }
        std::cout << "Processor initialized." << std::endl;
    }

    ~Processor() {
        std::cout << "Processor destroyed." << std::endl;
    }

    void processImage(const std::filesystem::path& inputPath,
                      const std::filesystem::path& outputPath,
                      const std::filesystem::path& shaderPath) {
        if (!m_initialized) {
            std::cerr << "Processor not initialized, cannot process image." << std::endl;
            return;
        }

        std::cout << "Processing " << inputPath.stem().string() << "..." << std::endl;

        // Construct the command to execute
        std::string command = m_cliPath;
        command += " render --runtime wgpu";
        command += " --image " + inputPath.string();
        command += " --out " + outputPath.string();
        command += " --preset " + shaderPath.string();

        int result = std::system(command.c_str());

        if (result != 0) {
            std::cerr << "Error processing file: " << inputPath.string() << std::endl;
            std::cerr << "Command failed with exit code: " << result << std::endl;
        }
    }

    bool isInitialized() const {
        return m_initialized;
    }

private:
    bool m_initialized = false;
    std::string m_cliPath;
};


// --- Main Application ---

int main(int argc, char* argv[]) {
    if (argc < 5) {
        std::cerr << "Usage: " << argv[0] << " <path_to_librashader_cli> <input_directory> <output_directory> <shader_path.slangp>" << std::endl;
        return 1;
    }

    std::string cliPath = argv[1];
    std::string inputDir = argv[2];
    std::string outputDir = argv[3];
    std::string shaderPath = argv[4];

    // Ensure output directory exists
    if (!std::filesystem::exists(outputDir)) {
        std::cout << "Output directory does not exist. Creating it: " << outputDir << std::endl;
        std::filesystem::create_directories(outputDir);
    }

    std::vector<std::filesystem::path> filesToProcess;
    getSortedImageStack(inputDir, filesToProcess);

    if (filesToProcess.empty()) {
        std::cerr << "No PNG files found in the input directory." << std::endl;
        return 1;
    }

    std::cout << "Found " << filesToProcess.size() << " images to process." << std::endl;

    Processor processor(cliPath);

    if (!processor.isInitialized()) {
        std::cerr << "Failed to initialize the processor. Exiting." << std::endl;
        return 1;
    }

    for (const auto& inputFile : filesToProcess) {
        std::filesystem::path outputFile = std::filesystem::path(outputDir) / inputFile.filename();
        processor.processImage(inputFile, outputFile, shaderPath);
    }

    std::cout << "Processing complete." << std::endl;

    return 0;
}
