# SPDX-License-Identifier: Apache-2.0
"""The clean room of ``wb_command``'s commands under random testing, one line each: what
:mod:`larmorx_validation.difftest.tools.workbench` draws, judged by value (``specs/wb-command.md`` §10).

``LARMORX_BIN`` names the ``larmorx`` program."""

from larmorx_validation.difftest.tools.workbench import line_tool

METRIC_MASK = line_tool("metric-mask", implementation="clean-room")
METRIC_FILL_HOLES = line_tool("metric-fill-holes", implementation="clean-room")
METRIC_REMOVE_ISLANDS = line_tool("metric-remove-islands", implementation="clean-room")
METRIC_RESAMPLE = line_tool("metric-resample", implementation="clean-room", weight=2)
METRIC_DILATE = line_tool("metric-dilate", implementation="clean-room", weight=2)
VOLUME_TO_SURFACE_MAPPING = line_tool(
    "volume-to-surface-mapping", implementation="clean-room", weight=3
)
CREATE_SIGNED_DISTANCE_VOLUME = line_tool(
    "create-signed-distance-volume", implementation="clean-room", weight=3
)
SURFACE_AFFINE_REGRESSION = line_tool("surface-affine-regression", implementation="clean-room")
SURFACE_APPLY_AFFINE = line_tool("surface-apply-affine", implementation="clean-room")
SURFACE_APPLY_WARPFIELD = line_tool("surface-apply-warpfield", implementation="clean-room")
SURFACE_MODIFY_SPHERE = line_tool("surface-modify-sphere", implementation="clean-room")
SURFACE_RESAMPLE = line_tool("surface-resample", implementation="clean-room")
SURFACE_SPHERE_PROJECT_UNPROJECT = line_tool(
    "surface-sphere-project-unproject", implementation="clean-room"
)
