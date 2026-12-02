#!/usr/bin/env python3
"""probe_engine.py - stand-in for a plugin engine script that setup/install.py copies into the project."""
import platform
import sys

print("PROBE-ENGINE-OK python %d.%d %s" % (sys.version_info[0], sys.version_info[1], platform.system()))
