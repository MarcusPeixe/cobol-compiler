       IDENTIFICATION DIVISION.
       PROGRAM-ID. LINE-SEQ.
       ENVIRONMENT DIVISION.
       INPUT-OUTPUT SECTION.
       FILE-CONTROL.
           SELECT LFILE ASSIGN TO "LINES.TXT"
               ORGANIZATION IS LINE SEQUENTIAL
               FILE STATUS IS WS-FS.
       DATA DIVISION.
       FILE SECTION.
       FD  LFILE.
       01  LREC PIC X(8).
       WORKING-STORAGE SECTION.
       01  WS-FS  PIC XX VALUE SPACES.
       01  WS-EOF PIC X  VALUE "N".
       PROCEDURE DIVISION.
           OPEN OUTPUT LFILE
           MOVE "ALPHA" TO LREC
           WRITE LREC
           MOVE "BETA" TO LREC
           WRITE LREC
           MOVE "GAMMA 12" TO LREC
           WRITE LREC
           CLOSE LFILE
           OPEN INPUT LFILE
           PERFORM UNTIL WS-EOF EQUAL "Y"
               READ LFILE
                   AT END
                       MOVE "Y" TO WS-EOF
                   NOT AT END
                       DISPLAY "[" LREC "]"
               END-READ
           END-PERFORM
           DISPLAY "EOF=" WS-FS
           CLOSE LFILE
           STOP RUN.
