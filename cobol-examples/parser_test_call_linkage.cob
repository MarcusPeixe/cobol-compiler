       IDENTIFICATION DIVISION.
       PROGRAM-ID. CALLLINK.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-ARG           PIC X(8) VALUE "HELLO".
       01  WS-RET           PIC 9(4) VALUE ZEROS.
       01  WS-DATE6         PIC 9(6).
       01  WS-DATE8         PIC 9(8).
       01  WS-DAY5          PIC 9(5).
       01  WS-DAY7          PIC 9(7).
       01  WS-DOW           PIC 9(1).
       01  WS-TIME          PIC 9(8).
       LINKAGE SECTION.
       01  LNK-IN           PIC X(8).
       PROCEDURE DIVISION USING LNK-IN.
           ACCEPT WS-DATE6 FROM DATE.
           ACCEPT WS-DATE8 FROM DATE YYYYMMDD.
           ACCEPT WS-DAY5 FROM DAY.
           ACCEPT WS-DAY7 FROM DAY YYYYDDD.
           ACCEPT WS-DOW FROM DAY-OF-WEEK.
           ACCEPT WS-TIME FROM TIME.
           CALL "SUBPROG" USING BY REFERENCE WS-ARG
                                BY CONTENT LNK-IN
                          RETURNING WS-RET.
           MOVE 0 TO RETURN-CODE.
           EXIT PROGRAM.
           GOBACK.
