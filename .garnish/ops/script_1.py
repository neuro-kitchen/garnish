# kitchen: command = My command
# kitchen: hint = What it does
import json, sys

input = json.load(sys.stdin)
context = input["context"]
print(json.dumps({"ok": True}))

import test
