# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Individual return destinations from year- and channel-specific ATO instructions."""

import json
from importlib.resources import files

from .outputs import ReturnDestination

_DATA = files("aus_accounting_mcp").joinpath("return_labels.json")
DESTINATIONS: dict[tuple[str, str, str], ReturnDestination] = {
    (row["year"], row["channel"], row["item"]): row["destination"]
    for row in json.loads(_DATA.read_text(encoding="utf-8"))
}
