import re
import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')

total = 0
for number, line in enumerate(sys.stdin.buffer.read().decode('utf-8').split('\n'), 1):
    text = line.strip(' \t\r')
    if text == '':
        continue
    if not re.fullmatch(r'-?[0-9]{1,100}', text):
        print(f'line {number}: invalid', file=sys.stderr)
        sys.exit(1)
    total += int(text)
print(total)
