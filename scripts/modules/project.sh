cmd_project() {

echo "========== PROJECT =========="

echo "Name      : Macksie"
echo "Branch    : $(git branch --show-current)"
echo "Commit    : $(git rev-parse --short HEAD)"

echo

echo "Components"

for d in android core linux protocol web deploy docs scripts
do
    if [ -d "$d" ]; then
        printf "  [OK] %s\n" "$d"
    else
        printf "  [--] %s\n" "$d"
    fi
done

echo

echo "Documentation"

find docs -maxdepth 2 -name "*.md" | sort

echo

echo "Git"

git status --short

echo

echo "Mission"

echo "Build the next-generation personal internet backbone."

}
