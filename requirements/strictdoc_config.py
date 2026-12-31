"""StrictDoc's settings for the areas that are written in it (#791). How to run it: README.md."""
from strictdoc.core.project_config import ProjectConfig


def create_config() -> ProjectConfig:
    return ProjectConfig(
        project_title="OV DJ: requirements",
        project_features=["TABLE_SCREEN", "TRACEABILITY_SCREEN", "DEEP_TRACEABILITY_SCREEN", "SEARCH", "REQIF"],
        # the Markdown areas (01 to 06) are not StrictDoc's
        include_doc_paths=["*.sdoc", "*.sgra"],
    )
