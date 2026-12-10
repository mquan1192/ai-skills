"""hook_auto.py - hooks/auto.py of a plugin: starts lib/aiskills/auto.py (run-hook.sh runs only files of hooks/).

Source: shared/hook_auto.py; tools/sync_shared.py copies it to plugins/<name>/hooks/auto.py. Standard library only.
"""
import os
import runpy
import sys

TARGET = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "lib", "aiskills", "auto.py")


def main():
    if not os.path.isfile(TARGET):
        return
    sys.argv = [TARGET] + sys.argv[1:]
    runpy.run_path(TARGET, run_name="__main__")


if __name__ == "__main__":
    try:
        main()
    except SystemExit:
        raise
    except Exception:  # a hook never fails the session
        pass
