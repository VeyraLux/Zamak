import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def lines_of(text):
    parts = text.split('\n')
    if parts[-1] == '':
        parts.pop()
    return parts


text = sys.stdin.buffer.read().decode('utf-8')

seen = set()
removed = 0
for line in lines_of(text):
    line = line.removesuffix('\r')
    if line in seen:
        removed += 1
        continue
    seen.add(line)
    print(line)
print(f'removed {removed}')
