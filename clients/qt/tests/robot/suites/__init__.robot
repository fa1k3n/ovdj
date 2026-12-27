*** Settings ***
Documentation     The desk, driven as a person would.
# A test that takes longer than this is stuck: it fails, and the suite goes on (#525). The longest takes about 13 s.
# One that needs more has a [Timeout] of its own, and says why. The whole run's limit is in guard.py.
Test Timeout      2 minutes
