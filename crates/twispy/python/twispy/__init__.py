from . import twispy
from .twispy import Cube3x3 as Cube3x3

__doc__ = twispy.__doc__
if hasattr(twispy, "__all__"):
    __all__: list[str] = []
    __all__.extend(twispy.__all__)
