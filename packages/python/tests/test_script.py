"""The decorators leave the function as it is and say what it is."""

import garnish


@garnish.op(family="Tables")
@garnish.param("limit", 4.0, min=0.0, unit="cm")
def keep_big(table: garnish.Table, limit: float = 4.0) -> garnish.Table:
    """Keep the rows with long petals."""
    return [r for r in table if r > limit]


def test_a_marked_function_is_called_as_written():
    assert keep_big([1.0, 5.0]) == [5.0]
    assert keep_big.__kitchen__["op"] == {"family": "Tables"}
    assert keep_big.__kitchen__["params"] == [{"name": "limit", "default": 4.0, "min": 0.0, "unit": "cm"}]
    assert garnish.Table.__kitchen_port__ == "table"


def test_bare_and_former_names():
    @garnish.op
    def a(table):
        return table

    @garnish.op(title="B", summary="what")
    def b(table):
        return table

    assert a.__kitchen__["op"] == {}
    assert b.__kitchen__["op"] == {"name": "B", "description": "what"}
