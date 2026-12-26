*** Settings ***
Documentation     Everything is reached without a mouse (#422): by a finger what a right click opens, by Tab and Return what is pressed.
Resource          ../resources/common.resource
Suite Setup       Start With A Song
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Song
    Start OV DJ Desktop
    ${reply}=    Other Client Sends    LOADBG 1-60 goals/rock-the-rink
    Should Start With    ${reply}    20

Tab To
    [Documentation]    Presses Tab until the item, or what is in it, has the ring.
    [Arguments]    ${name}    ${most}=60
    FOR    ${i}    IN RANGE    ${most}
        Press Key    Tab
        ${there}=    Has The Keys    ${name}
        IF    ${there}    RETURN
    END
    Fail    Tab does not come to ${name}

*** Test Cases ***
A Finger Held Opens The Menu Of A Lane
    [Tags]    DC-160
    Go To    planning
    Hold Finger On    plan-1-60-head    down=0.1
    Should Be Visible    lane-menu-edit
    Take Screenshot    touch-menu
    Press Key    Escape
    Should Not Be Visible    lane-menu-edit
    # a short touch only chooses the lane
    Hold Finger On    plan-1-60-head    0.05    down=0.1
    Sleep    0.3s
    Should Not Be Visible    lane-menu-edit

Tab Reaches The Switches Of Setup
    [Tags]    DC-161
    Go To Setup    look
    ${was}=    Get Property    toggle-beat    on
    Tab To    toggle-beat
    Take Screenshot    switch-ring
    Press Key    Return
    ${now}=    Get Property    toggle-beat    on
    Should Not Be Equal    ${was}    ${now}
    Press Key    Space
    ${now}=    Get Property    toggle-beat    on
    Should Be Equal    ${was}    ${now}

Tab Reaches The Shortcuts Of In-game And Space Stays The Music's
    [Tags]    DC-161
    Go To    in-game
    Tab To    ovcp-announce
    Take Screenshot    ingame-ring
    Press Key    Return
    Item Property Should Be    ovcp-announce    on    true
    Press Key    Space
    Sleep    0.5s
    Item Property Should Be    ovcp-announce    on    true
    Press Key    Return
    Item Property Should Be    ovcp-announce    on    false
    Tab To    ovcp-nav-planning
    Press Key    Return
    Should Be Visible    view-planning
    # the button that had the keys is gone: F1 to F8 and Esc work on
    Press Key    F1
    OVCP Log Should Contain    → PLAY 1-60    timeout=3s
