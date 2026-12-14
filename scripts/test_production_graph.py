"""Fail-closed supply chain fixtures. Never change the actual packages or assets."""
import json
import unittest
from unittest.mock import patch

import production_graph as graph


class GraphTests(unittest.TestCase):
    def test_version_and_source(self):
        package = dict(name="shell", version="2", source="registry+fixture")
        ids = {("shell","1","registry+fixture")}
        self.assertFalse(graph.in_production(package, ids))
        ids.add(("shell","2","registry+fixture"))
        self.assertTrue(graph.in_production(package, ids))
        with self.assertRaises(ValueError):
            graph.in_production(dict(package, source="registry+other"), ids)

    def test_build_only_and_missing_graph(self):
        metadata = json.dumps({"packages":[dict(name=n,version="1",source=None,id=n)
                                          for n in ("shell","builder")]})
        with patch.object(graph,"cargo",side_effect=[metadata,"shell v1","shell v1\nbuilder v1"]), \
             patch.object(graph.Path,"write_text"):
            self.assertIn(("builder","1",None), graph.graph("Cargo.toml","fixture","shell"))
        with patch.object(graph,"cargo",side_effect=[metadata,""]):
            with self.assertRaises(ValueError):
                graph.graph("Cargo.toml","fixture","shell")

    def test_modified_artwork(self):
        graph.assets()
        with patch.object(graph.Path,"read_bytes",return_value=b"changed"):
            with self.assertRaises(AssertionError):
                graph.assets()


if __name__ == "__main__":
    unittest.main()
