       IDENTIFICATION DIVISION.
       PROGRAM-ID. STRINGS.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 WS-FIRST     PIC X(10) VALUE "JOHN".
       01 WS-LAST      PIC X(10) VALUE "SMITH".
       01 WS-FULL      PIC X(20) VALUE SPACES.
       01 WS-SHORT     PIC X(6)  VALUE SPACES.
       01 WS-PTR       PIC 99    VALUE 1.
       01 WS-CSV       PIC X(20) VALUE "12,AB  CD,,XYZ".
       01 WS-NUM       PIC 9(3)  VALUE 0.
       01 WS-A         PIC X(4)  VALUE SPACES.
       01 WS-B         PIC X(4)  VALUE SPACES.
       01 WS-C         PIC X(4)  VALUE SPACES.
       01 WS-DELIM     PIC X(2)  VALUE SPACES.
       01 WS-COUNT     PIC 99    VALUE 0.
       01 WS-TALLY     PIC 99    VALUE 0.
       PROCEDURE DIVISION.
       MAIN.
           STRING WS-FIRST DELIMITED BY SPACE
                  ", " DELIMITED BY SIZE
                  WS-LAST DELIMITED BY SPACE
                  INTO WS-FULL
           END-STRING
           DISPLAY "[" WS-FULL "]"
           STRING "AB" "CD" DELIMITED BY SIZE
                  INTO WS-SHORT WITH POINTER WS-PTR
           END-STRING
           STRING "EFGH" DELIMITED BY SIZE
                  INTO WS-SHORT WITH POINTER WS-PTR
                  ON OVERFLOW DISPLAY "STRING OVERFLOW"
                  NOT ON OVERFLOW DISPLAY "NO OVERFLOW"
           END-STRING
           DISPLAY "[" WS-SHORT "] " WS-PTR
           UNSTRING WS-CSV DELIMITED BY "," OR ALL SPACE
                  INTO WS-NUM
                       WS-A DELIMITER IN WS-DELIM COUNT IN WS-COUNT
                       WS-B
                       WS-C
                  TALLYING IN WS-TALLY
                  ON OVERFLOW DISPLAY "UNSTRING OVERFLOW"
                  NOT ON OVERFLOW DISPLAY "UNSTRING OK"
           END-UNSTRING
           DISPLAY WS-NUM "|" WS-A "|" WS-DELIM "|" WS-COUNT
           DISPLAY WS-B "|" WS-C "|" WS-TALLY
           MOVE 1 TO WS-PTR
           UNSTRING WS-CSV DELIMITED BY ","
                  INTO WS-A WS-B
                  WITH POINTER WS-PTR
                  ON OVERFLOW DISPLAY "UNSTRING OVERFLOW " WS-PTR
           END-UNSTRING
           STOP RUN.
