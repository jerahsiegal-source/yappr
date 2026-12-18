"""Yappr is now one Windows program, yappr.exe (see README.md). This tiny package is only the bridge that
moves a copy installed under Python Yappr over to it: older versions update themselves by fetching the new code
and starting `pythonw -m yappr`, so that command now fetches yappr.exe once and starts it. Standard library only.
"""
__version__ = "0.2.0"
