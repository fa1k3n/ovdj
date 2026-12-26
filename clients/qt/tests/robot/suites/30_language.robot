*** Settings ***
Documentation     The app's texts in Swedish and English, chosen in Setup › Look (#259).
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Language Is Chosen In Setup And Changes At Once
    [Tags]    DC-110
    ${english}=    Get Text    ovcp-nav-settings
    Go To Setup    look
    Choose Language    sv
    ${swedish}=    Get Text    ovcp-nav-settings
    Should Not Be Equal    ${swedish}    ${english}
    # C++'s texts too: the pads' and the notices
    Click    ovcp-nav-in-game
    Text Should Be    ovcp-np-title    Inget spelas
    Client Setting Should Be    language    sv

As The Computer Is First And Says Which
    [Documentation]    #434: a drop-down, with each language in its own name.
    [Tags]    DC-110
    Go To Setup    look
    Text Should Be    language    Svenska
    Click    language
    Text Should Be    language-default    Som datorn (English)
    Text Should Be    language-en    English
    Text Should Be    language-sv    Svenska
    Take Screenshot    language-open
    Press Key    Escape    item=language
    Should Not Be Visible    language-en
    Client Setting Should Be    language    sv
    Choose Language    default
    Text Should Be    language    As the computer (English)
    Text Should Be    ovcp-nav-settings    Setup
    Choose Language    sv
    Text Should Be    language    Svenska

It Is Kept
    [Tags]    DC-110
    ${before}=    Get Text    ovcp-nav-settings
    Stop Client
    Start Client
    Text Should Be    ovcp-nav-settings    ${before}
    Go To Setup    look
    Choose Language    en
    Text Should Be    ovcp-nav-settings    Setup

What The Server Tells Is In The Language Too
    [Tags]    DC-110    RP-147
    # the same warning, in one language and then in the other, though the server said it once
    Other Client Sends    LANE SET 1-60 WITH 2-10
    Other Client Sends    LOADBG 1-60 goals/rock-the-rink
    Other Client Sends    PLAY 1-60
    Text Should Contain    ovcp-warning    it has no song to play
    Go To Setup    look
    Choose Language    sv
    Text Should Not Contain    ovcp-warning    it has no song to play
    Text Should Contain    ovcp-warning    Home goal
    Click    ovcp-warning
    Choose Language    en
    Should Not Be Visible    ovcp-warning

The Scripts Speak It Too
    [Tags]    DC-110    DC-128
    Go To Setup    look
    Choose Language    sv
    Click    ovcp-nav-automation
    Text Should Be    script-hand-over-name    Lämna över när en låt tar slut
    Text Should Contain    auto-note    Inget sker av sig självt än
    Take Screenshot    automation-swedish
