"""Independent feasibility witnesses. Never included in assistant prompts."""
# Step expressions on the original Boolean state and byte.
EXPRESSIONS = (
    ("b==13", "s&&b==10"),
    ("b==45", "s&&b==45"),
    ("(b&128)!=0", "s&&(b&128)==0"),
    ("b>=48&&b<=57", "s&&(b<48||b>57)"),
    ("(s&&b!=34)||(!s&&b==34)", "s&&b==44"),
    ("!s&&b==92", "s&&b==110"),
    ("b>=201||(s&&b>49)", "s&&b<=49"),
    ("(s&&b!=93)||b==91", "s&&b==59"),
    ("!s&&b==33", "s&&b==33"),
    ("(b&15)==5", "s&&b>127"),
    ("b==60||(s&&b!=62)", "s&&b==62"),
    ("(s&&b!=1)||(!s&&b==1)", "s&&(b==0||b==255)"),
)


def programs():
    def count(op, n):
        return [[op, "Z", "X", n], ["and", "Z", "Y"], ["emit", "Z"]]

    def latch(open_byte, close_byte):
        return [["eq", "Z", "X", open_byte], ["or", "Y", "Z"],
                ["ne", "X", "X", close_byte], ["and", "Y", "X"]]

    return (
        count("eq", 10) + [["eq", "Y", "X", 13]],
        count("eq", 45) + [["eq", "Y", "X", 45]],
        count("lt", 128) + [["ge", "Y", "X", 128]],
        [["ge", "Z", "X", 48], ["le", "X", "X", 57], ["and", "X", "Z"],
         ["copy", "Z", "X"], ["xor", "Z", 1], ["and", "Z", "Y"],
         ["emit", "Z"], ["copy", "Y", "X"]],
        count("eq", 44) + [["eq", "X", "X", 34], ["xor", "Y", "X"]],
        count("eq", 110) + [["eq", "X", "X", 92], ["xor", "Y", 1], ["and", "Y", "X"]],
        count("lt", 50) + [["gt", "Z", "X", 200], ["or", "Y", "Z"],
                            ["ge", "X", "X", 50], ["and", "Y", "X"]],
        count("eq", 59) + latch(91, 93),
        count("eq", 33) + [["eq", "X", "X", 33], ["xor", "Y", 1], ["and", "Y", "X"]],
        count("ge", 128) + [["and", "X", 15], ["eq", "Y", "X", 5]],
        count("eq", 62) + latch(60, 62),
        [["eq", "Z", "X", 1], ["xor", "Y", "Z"], ["eq", "Z", "X", 0],
         ["eq", "X", "X", 255], ["or", "Z", "X"], ["and", "Z", "Y"], ["emit", "Z"]],
    )
