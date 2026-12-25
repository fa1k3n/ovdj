*** Settings ***
Documentation     What is not saved: the bottom line and the Sessions page say the same, in the same colour (#346).
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
It Is Saved
    Text Should Be    footer-session    Session Test
    Go To    sessions
    Text Should Be    session-current    Test
    Text Should Be    session-status    Saved: no changes since.
    The Colours Are The Same

It Has Unsaved Changes
    Text Should Be    footer-session    Session Test · unsaved changes
    Go To    sessions
    Text Should Be    session-current    Test
    Text Should Contain    session-status    Unsaved changes.
    The Colours Are The Same

It Is Not Saved
    Text Should Be    footer-session    Session not saved
    Go To    sessions
    Text Should Be    session-current    Not saved yet
    Text Should Be    session-status    Give it a name to keep it.
    The Colours Are The Same

The Colours Are The Same
    ${page}=    Get Property    session-status    color
    Item Property Should Be    footer-session    color    ${page}

*** Test Cases ***
The Bottom Line And Sessions Agree
    [Tags]    DC-40
    OVCP Send    LOADBG 1-40 goals/rock-the-rink
    OVCP Send    LOADBG 1-40 pause/organ-loop
    It Is Not Saved
    Type Into    session-name    Test
    Click    btn-saveas
    It Is Saved
    # a change in the Set list, and saved
    Go To    planning
    Click    plan-view-timeline
    Drag    tl-tool-mix    tl-1-40-song-1
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Text Should Be    footer-session    Session Test · unsaved changes
    Take Screenshot    unsaved
    It Has Unsaved Changes
    Click    btn-save
    It Is Saved
    # undone, it is as it was saved
    Go To    planning
    Drag    tl-tool-delay    tl-1-40-song-1
    Text Should Be    tl-1-40-song-2-join    Delay 1 s
    Text Should Be    footer-session    Session Test · unsaved changes
    Press Key    Z    ctrl    item=timeline
    Text Should Be    footer-session    Session Test
    # a lane's own setting, and the session loaded again
    Click    tl-1-40-auto
    It Has Unsaved Changes
    Click    session-0-continue
    Click    session-0-continue
    It Is Saved
    # deleted, it is saved nowhere
    Click    session-0-delete
    Click    session-0-delete
    It Is Not Saved
