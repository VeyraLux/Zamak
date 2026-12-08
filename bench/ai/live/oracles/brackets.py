import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def lines_of(text):
    parts = text.split('\n')
    if parts[-1] == '':
        parts.pop()
    return parts


text = sys.stdin.buffer.read().decode('utf-8')

PAIRS = {')': '(', ']': '[', '}': '{'}
for line in lines_of(text):
    stack = []
    ok = True
    for ch in line:
        if ch in '([{':
            stack.append(ch)
        elif ch in PAIRS:
            if not stack or stack.pop() != PAIRS[ch]:
                ok = False
                break
    print('ok' if ok and not stack else 'bad')
