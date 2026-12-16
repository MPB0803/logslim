# Contributing to LogSlim

Thank you for your interest in contributing to LogSlim! 🎉

## How to Contribute

### Reporting Bugs

If you find a bug, please open an issue with:
- A clear description of the problem
- Steps to reproduce
- Expected vs actual behavior
- Your OS and Rust version

### Suggesting Features

Feature requests are welcome! Please:
- Check if the feature has already been requested
- Explain the use case and benefits
- Provide examples if possible

### Pull Requests

1. **Fork the repository**
2. **Create a branch** for your feature/fix
   ```bash
   git checkout -b feature/my-awesome-feature
   ```
3. **Make your changes**
   - Write clear, commented code
   - Follow Rust best practices
   - Add tests if applicable
4. **Test your changes**
   ```bash
   cargo test
   cargo build --release
   ```
5. **Commit with a clear message**
   ```bash
   git commit -m "Add feature: description"
   ```
6. **Push and create a Pull Request**

### Code Style

- Follow Rust standard formatting (`cargo fmt`)
- Run clippy for lints (`cargo clippy`)
- Keep functions focused and readable
- Add comments for complex logic

### Development Setup

```bash
# Clone the repo
git clone https://github.com/YOUR_USERNAME/logslim.git
cd logslim

# Build
cargo build

# Run tests
cargo test

# Run the tool
cargo run -- analyze test_logs
```

## Questions?

Feel free to open an issue for any questions or discussions.

Thank you for contributing! 🚀
