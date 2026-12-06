cmd_workspace() {

mkdir -p .macksie
touch .macksie/state.txt .macksie/todo.txt .macksie/notes.txt

while true
do
clear

echo "============= WORKSPACE ============="
echo
echo "STATE:"
cat .macksie/state.txt 2>/dev/null
echo
echo "TODO:"
tail -10 .macksie/todo.txt
echo
echo "Type commands like:"
echo "  state Build dashboard"
echo "  todo Build homepage"
echo "  note Fixed login bug"
echo "  notes"
echo "  exit"
echo

read -erp "Workspace> " line

cmd="${line%% *}"
arg="${line#* }"

case "$cmd" in

state)
echo "$arg" > .macksie/state.txt
;;

todo)
echo "[ ] $arg" >> .macksie/todo.txt
;;

note)
echo "$(date '+%F %T')  $arg" >> .macksie/notes.txt
;;

notes)
clear
cat .macksie/notes.txt
read -n1 -rsp "Press any key..."
;;

exit|quit)
break
;;

*)
echo
echo "Unknown command."
sleep 1
;;

esac

done

}
