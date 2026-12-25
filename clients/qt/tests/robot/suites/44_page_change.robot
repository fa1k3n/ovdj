*** Settings ***
Documentation     Changing page with the menu (#416): the new page is there at once, and a page that is kept is as new when it is opened.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Variables ***
# ms from the click to the first frame with the page: a tenth of a second is what feels like at once. 25 where this was built
${AT ONCE}        100

*** Test Cases ***
Every Page Is There At Once
    [Tags]    DC-153
    # the first visit too, when the pages were made ready after the start
    Sleep    6s
    FOR    ${view}    IN    planning    tracks    mixer    automation    sessions    settings
        ${there}=    Evaluate    []
        ${back}=    Evaluate    []
        FOR    ${i}    IN RANGE    5
            ${ms}=    Time To Page    ${view}
            ${there}=    Evaluate    $there + [$ms]
            ${ms}=    Time To Page    in-game
            ${back}=    Evaluate    $back + [$ms]
        END
        # the middle one: another program may take the computer for a moment
        Should Be True    sorted($there)[2] < ${AT ONCE}    ${view}: ${there}
        Should Be True    sorted($back)[2] < ${AT ONCE}    ${view} to in-game: ${back}
    END

A Page Left Rests, And Is As New When It Is Opened
    [Tags]    DC-153
    Go To    sessions
    Type Into    team-home-name    Half a na
    Go To    planning
    # Ctrl+Z is the Set list's: on another page it takes nothing back
    Click    plan-add-1
    Type Into    lane-name    Kept
    Press Key    Return    item=lane-name
    OVCP Log Should Contain    → LANE ADD 1-70 Kept
    Should Be Visible    plan-1-70
    Go To    mixer
    Press Key    z    ctrl
    Go To    planning
    Should Be Visible    plan-1-70
    Should Not Be Visible    lane-dialog
    Go To    sessions
    Text Should Be    team-home-name    ${EMPTY}

What Was Searched For Is Gone When The Page Is Opened Again
    [Tags]    DC-153
    Go To    tracks
    Type Into    media-search    nothing is called this
    Text Should Be    media-tip    Nothing found.
    Go To    mixer
    Go To    tracks
    Text Should Be    media-search    ${EMPTY}

What Is Open Over In-game Is Closed When It Is Left
    [Tags]    DC-153
    Go To    in-game
    Click    ingame-edit
    Should Be Visible    edit-ingame
    Go To    tracks
    Go To    in-game
    Should Not Be Visible    edit-ingame
