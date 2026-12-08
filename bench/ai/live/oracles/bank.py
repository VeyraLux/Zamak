import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')

ARITY = {'open': 1, 'deposit': 2, 'withdraw': 2, 'transfer': 3, 'balance': 1}

balances = {}
status = 0


def amount_ok(text):
    return text.isascii() and text.isdigit() and int(text) >= 1


def run(words):
    command, args = words[0], words[1:]
    if command not in ARITY:
        return 'unknown command'
    if len(args) != ARITY[command]:
        return 'bad arguments'
    if command in ('deposit', 'withdraw', 'transfer') and not amount_ok(args[-1]):
        return 'bad arguments'
    if command == 'open':
        if args[0] in balances:
            return 'account exists'
        balances[args[0]] = 0
        return None
    names = args[:2] if command == 'transfer' else args[:1]
    if any(name not in balances for name in names):
        return 'no such account'
    if command == 'balance':
        print(f'{args[0]}: {balances[args[0]]}')
        return None
    amount = int(args[-1])
    if command == 'deposit':
        balances[args[0]] += amount
        return None
    if command == 'transfer' and args[0] == args[1]:
        return 'same account'
    if balances[args[0]] < amount:
        return 'insufficient funds'
    balances[args[0]] -= amount
    if command == 'transfer':
        balances[args[1]] += amount
    return None


for number, line in enumerate(sys.stdin.buffer.read().decode('utf-8').split('\n'), 1):
    words = line.split()
    if not words:
        continue
    reason = run(words)
    if reason:
        print(f'line {number}: {reason}')
        status = 1

print(f'accounts: {len(balances)}, total: {sum(balances.values())}')
sys.exit(status)
