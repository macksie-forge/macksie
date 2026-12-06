cmd_think() {

clear
echo "==============================================="
echo "        MACKSIE THINK ENGINE"
echo "==============================================="
echo

echo "Mission:"
echo "  Build the world's best personal internet backbone."

echo
echo "Current Goal:"
echo "  ${GOAL:-No goal set}"

echo
echo "Last Decision:"
[ -f .macksie_last ] && cat .macksie_last || echo "  None"

echo
while true
do
    printf "Think> "
    read -r cmd || break

    case "$cmd" in
        quit|exit)
            break
            ;;
        goal*)
            GOAL="${cmd#goal }"
            echo "$GOAL" > .macksie_last
            echo "Goal updated."
            ;;
        status)
            cmd_project
            ;;
        website)
            cmd_website
            ;;
        doctor)
            cmd_doctor
            ;;
        ai)
            cmd_ai
            ;;
        *)
            echo
            echo "Unknown."
            ;;
    esac
done

}
