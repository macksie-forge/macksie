cmd_knowledge() {

python3 <<'PY'
import json

with open(".macksie/knowledge.json") as f:
    k=json.load(f)

print()
print("="*60)
print("              KNOWLEDGE GRAPH")
print("="*60)
print()

print("Mission")
print("--------")
print(k["mission"])
print()

print("Goals")
print("-----")
for g in k["goals"]:
    print("•",g)

print()
print("Ideas     :",len(k["ideas"]))
print("Problems  :",len(k["problems"]))
print("Solutions :",len(k["solutions"]))
print("Decisions :",len(k["decisions"]))
print()
PY

}
