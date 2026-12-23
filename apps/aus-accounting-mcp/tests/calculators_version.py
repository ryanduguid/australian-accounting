# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""The one version the calculators executable under test must report.

The workspace leaves the calculators' wheel out, so the suite there runs a build of
this checkout. The application's own lock installs the published wheel, which the
adapter finds first. The checkout can be a patch ahead of that wheel. This reads the
source of whichever one runs, never the executable's own answer.
"""

import os
from importlib.metadata import PackageNotFoundError, version
from pathlib import Path

from aus_accounting_mcp.adapters import tax

VERSION_FILE = Path(__file__).resolve().parents[3] / "packages" / tax.CALCULATORS / "VERSION"


def _expected() -> str:
    # An executable the run supplies comes before the installed wheel, and is a source build.
    if not os.environ.get(tax.BINARY_VARIABLE):
        try:
            return version(tax.CALCULATORS)
        except PackageNotFoundError:
            pass
    return VERSION_FILE.read_text(encoding="utf-8").strip()


# Read once, before any test changes the environment.
EXPECTED = _expected()
