"""Shared core of the ai-skills plugins: configuration, string tables, installer.

The source lives in ``shared/aiskills/`` of the repository. ``tools/sync_shared.py`` copies it into
``plugins/<name>/lib/aiskills/`` so that every plugin stays self-contained. Do not edit the copies.
Standard library only, Python 3.8+.
"""

CORE_VERSION = "1.0.0"
