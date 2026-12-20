"""Run an explicit local unittest module, requiring at least one passing test."""
from importlib import import_module
import sys
import unittest


def run(suite):
    if not suite.countTestCases():
        return False
    result = unittest.TextTestRunner().run(suite)
    return result.wasSuccessful() and result.testsRun > len(result.skipped) + len(result.expectedFailures)


if __name__ == "__main__":
    if sys.argv[1:] not in (["test_harness"], ["test_handbook"], ["test-secret-guard"], ["test-package-tokapen"], ["test_package_macos"], ["test_collect_licenses"]):
        sys.exit("Unknown test suite.")
    tests = unittest.defaultTestLoader.loadTestsFromModule(import_module(sys.argv[1]))
    if not run(tests):
        sys.exit("Empty or unsuccessful test suite.")
