cmd_doctor() {

echo "Git:"
command -v git >/dev/null && echo " OK"

echo "Curl:"
command -v curl >/dev/null && echo " OK"

echo "Rust:"
command -v cargo >/dev/null && cargo --version

echo "Ollama:"
command -v ollama >/dev/null && ollama --version
}
