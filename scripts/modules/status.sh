cmd_status() {
echo "Project: Macksie"
echo "Branch : $(git branch --show-current)"
echo "Commit : $(git rev-parse --short HEAD)"
echo
git status --short
}
