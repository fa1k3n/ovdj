"""The names people see (#254), for the tests: ${PRODUCT} and ${LONG_NAME}, from the one place they are written."""
import re
from pathlib import Path

_js = (Path(__file__).resolve().parents[5] / "clients/ovcp-web/names.js").read_text(encoding="utf-8")
PRODUCT, LONG_NAME = (re.search(rf"^const {n} = '(.+)';$", _js, re.M)[1] for n in ("PRODUCT", "LONG_NAME"))
