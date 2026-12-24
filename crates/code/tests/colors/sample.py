#!/usr/bin/env python3
import os

@dataclass
class Ponto:
    """Docstring."""
    def dist(self, outro) -> float:
        return (self.x - outro.x) ** 2  # comentário
