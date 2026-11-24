import json

from garnish.plot import aes, geom_bar, geom_errorbar, geom_point, ggplot, jitter, labs


def test_figures_are_data_and_draw(tmp_path):
    table = tmp_path / "rates.csv"
    table.write_text("condition,rate\nwt,1\nwt,2\nwt,3\nko,4\nko,6\nko,8\n")
    fig = (ggplot(aes(x="condition", y="rate")) + geom_bar() + geom_errorbar()
           + geom_point(position=jitter(0.2)) + labs(title="Rates"))
    spec = json.loads(fig.to_json())
    assert [layer["geom"] for layer in spec["layers"]] == ["bar", "error_bar", "point"]
    svg = fig.svg(table)
    assert svg.startswith("<svg") and "Rates" in svg
    fig.save(table, tmp_path / "rates.svg")
    assert (tmp_path / "rates.svg").read_text().startswith("<svg")
    assert fig.data(table)._repr_svg_() == svg
