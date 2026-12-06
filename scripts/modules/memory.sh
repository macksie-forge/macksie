cmd_memory() {

LOG=".macksie/memory.log"

touch "$LOG"

while true
do
    echo
    echo "Memory Commands"
    echo "---------------"
    echo "remember <text>"
    echo "history"
    echo "clear"
    echo "exit"
    echo

    printf "Memory> "
    read -r input || break

    case "$input" in

        remember*)
            text="${input#remember }"
            printf "[%s] %s\n" "$(date '+%F %T')" "$text" >> "$LOG"
            echo "Stored."
            ;;

        history)
            tail -20 "$LOG"
            ;;

        clear)
            > "$LOG"
            echo "Memory cleared."
            ;;

        exit|quit)
            break
            ;;

        *)
            echo "Unknown command."
            ;;
    esac
done

}
