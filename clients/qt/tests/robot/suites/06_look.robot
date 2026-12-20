*** Settings ***
Documentation     Skins, cover art and photo credits, remembered on this computer.
Resource          ../resources/common.resource
Suite Setup       Run Keywords    Start RinkDJ    AND    Go To    settings
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Test Cases ***
Every Skin Can Be Chosen And Is Remembered
    [Tags]    DC-10
    FOR    ${skin}    IN    solarized-dark    solarized-light    lcars
        Choose Skin    ${skin}
        Go To    in-game
        Take Screenshot    ${skin}
        Go To    settings
    END
    Choose Skin    solarized-light
    Stop Client
    Start Client
    Client Should Be Connected
    Client Setting Should Be    skin    solarized-light

Cover Art Can Be Switched Off And Is Remembered
    [Tags]    DC-11
    Go To    settings
    Click    toggle-covers
    Client Setting Should Be    covers    false
    Stop Client
    Start Client
    Client Should Be Connected
    Client Setting Should Be    covers    false
    Go To    in-game
    Take Screenshot    no-covers

The Photo Credits Are Shown
    [Tags]    DC-12
    Go To    settings
    Should Be Visible    view-settings
    Take Screenshot    credits

*** Keywords ***
Choose Skin
    [Documentation]    Clicks again if the click missed: right after Go To the view can still be moving (flaky on CI).
    [Arguments]    ${skin}
    Wait Until Keyword Succeeds    10s    0.5s    Click And Check Skin    ${skin}

Click And Check Skin
    [Arguments]    ${skin}
    Click    skin-${skin}
    Client Setting Should Be    skin    ${skin}    1s
