cmd_chat() {

echo
echo "======================================"
echo " MACKSIE AI TERMINAL"
echo "======================================"
echo
echo "Type 'exit' to leave."
echo

while true
do
    printf "You > "
    read -r input || break

    case "$input" in
        exit)
            break
            ;;
        status)
            cmd_status
            ;;
        project)
            cmd_project
            ;;
        website)
            cmd_website
            ;;
        doctor)
            cmd_doctor
            ;;
        *)
            echo
            echo "Macksie > I don't know that command yet."
            echo "           (Soon this will be connected to the AI.)"
            echo
            ;;
    esac
done

}
