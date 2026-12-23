*** Settings ***
Documentation     The app's texts in Swedish and English, chosen in Setup › Look (#259).
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Language Is Chosen In Setup And Changes At Once
    [Tags]    DC-110
    ${english}=    Get Text    rcp-nav-settings
    Go To Setup    look
    Click    language-sv
    ${swedish}=    Get Text    rcp-nav-settings
    Should Not Be Equal    ${swedish}    ${english}
    # C++'s texts too: the pads' and the notices
    Click    rcp-nav-in-game
    Text Should Be    rcp-np-title    Inget spelas
    Client Setting Should Be    language    sv

It Is Kept
    [Tags]    DC-110
    ${before}=    Get Text    rcp-nav-settings
    Stop Client
    Start Client
    Text Should Be    rcp-nav-settings    ${before}
    Go To Setup    look
    Click    language-en
    Text Should Be    rcp-nav-settings    Setup
