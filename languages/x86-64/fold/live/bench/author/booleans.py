"""Read a pair of Boolean rules shared by the C11 and Rust controls.

The only variables are the old Boolean state s and an unsigned byte b.
Comparison operands are b or (b & DEC) on the left and DEC on the right.
Boolean grouping and negation share one nesting limit.
"""

import json
import operator
import re


MAX_RAW = 4096
MAX_EXPR = 1024
MAX_TOKENS = 192
MAX_NESTING = 24

_TOKEN = re.compile(r"[a-z]+|[0-9]+|&&|\|\||==|!=|<=|>=|[()!<>&]")
_RELATIONS = {
    "<": operator.lt, "<=": operator.le, "==": operator.eq,
    "!=": operator.ne, ">=": operator.ge, ">": operator.gt,
}


def _tokens(text):
    if type(text) is not str or len(text) > MAX_EXPR:
        raise ValueError("expected a bounded expression string")
    pos = 0
    tokens = []
    while pos < len(text):
        if text[pos] in " \t\r\n":
            pos += 1
            continue
        match = _TOKEN.match(text, pos)
        if not match:
            raise ValueError("invalid expression character")
        if len(tokens) == MAX_TOKENS:
            raise ValueError("too many tokens")
        tokens.append(match.group())
        pos = match.end()
    tokens.append("")  # End marker, never matched by the scanner.
    return tokens


class _Parser:
    def __init__(self, text):
        self.tokens = _tokens(text)
        self.pos = 0

    def _accept(self, symbol):
        if self.tokens[self.pos] != symbol:
            return False
        self.pos += 1
        return True

    def _decimal(self):
        token = self.tokens[self.pos]
        if (not token.isdecimal() or len(token) > 3 or
                (len(token) > 1 and token[0] == "0") or int(token) > 255):
            raise ValueError("expected a canonical decimal byte")
        self.pos += 1
        return int(token)

    def _unary(self, depth, allow_comparison=True):
        token = self.tokens[self.pos]
        if token in ("!", "(") and depth >= MAX_NESTING:
            raise ValueError("nesting too deep")
        if self._accept("!"):
            # !b == 1 would negate a byte. Require !(b == 1).
            return ("!", self._unary(depth + 1, False))
        if token in ("s", "true", "false"):
            self.pos += 1
            return (token,)

        mask = None
        if self._accept("("):
            if self.tokens[self.pos:self.pos + 2] != ["b", "&"]:
                node = self._or(depth + 1)
                if not self._accept(")"):
                    raise ValueError("expected closing parenthesis")
                return node
            self.pos += 2
            mask = self._decimal()
            if not self._accept(")"):
                raise ValueError("expected closing mask parenthesis")
        elif not self._accept("b"):
            raise ValueError("expected a Boolean expression")

        relation = self.tokens[self.pos]
        if not allow_comparison or relation not in _RELATIONS:
            raise ValueError("expected an unambiguous byte comparison")
        self.pos += 1
        return ("compare", mask, relation, self._decimal())

    def _and(self, depth):
        node = self._unary(depth)
        while self._accept("&&"):
            node = ("&&", node, self._unary(depth))
        return node

    def _or(self, depth):
        node = self._and(depth)
        while self._accept("||"):
            node = ("||", node, self._and(depth))
        return node

    def tree(self):
        node = self._or(0)
        if self.tokens[self.pos]:
            raise ValueError("unexpected trailing token")
        return node


def _render(node):
    tag = node[0]
    if tag == "compare":
        _, mask, relation, number = node
        left = "b" if mask is None else f"(b & {mask})"
        return f"({left} {relation} {number})"
    if tag == "!":
        return f"(!{_render(node[1])})"
    if tag in ("&&", "||"):
        return f"({_render(node[1])} {tag} {_render(node[2])})"
    return {"s": "(s)", "true": "(true)", "false": "(false)"}[tag]


def _bit(node, s, b):
    tag = node[0]
    if tag == "compare":
        _, mask, relation, number = node
        return _RELATIONS[relation](b if mask is None else b & mask, number)
    if tag == "!":
        return not _bit(node[1], s, b)
    if tag == "&&":
        return _bit(node[1], s, b) and _bit(node[2], s, b)
    if tag == "||":
        return _bit(node[1], s, b) or _bit(node[2], s, b)
    return s if tag == "s" else tag == "true"


def parse(raw: str) -> tuple[str, str, bytes]:
    """Return canonical next/event expressions and a state-major 2 x 256 table.

    Each byte is next + 2 * event. Both rules read the same old state.
    Invalid JSON, shape, syntax or limits raise ValueError.
    """
    if type(raw) is not str or len(raw) > MAX_RAW:
        raise ValueError("expected a bounded JSON string")
    try:
        pair = json.loads(raw)
    except (ValueError, RecursionError):
        raise ValueError("invalid JSON") from None
    if type(pair) is not list or len(pair) != 2:
        raise ValueError("expected a pair of Boolean expressions")
    successor, event = (_Parser(text).tree() for text in pair)
    table = bytes(_bit(successor, s, b) + 2 * _bit(event, s, b)
                  for s in (False, True) for b in range(256))
    return _render(successor), _render(event), table
