# SPDX-License-Identifier: Apache-2.0
"""``python -m larmorx.pipelines.larmorprepx``: same as the ``larmorprepx`` command."""

import sys

from larmorx.pipelines.larmorprepx.cli import main

if __name__ == "__main__":  # (its own processes import this file too)
    sys.exit(main())
