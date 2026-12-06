cmd_ai() {
echo "Installed models:"
ollama list 2>/dev/null || true
echo
echo "Running:"
ollama ps 2>/dev/null || true
}
