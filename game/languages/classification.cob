       IDENTIFICATION DIVISION.
       PROGRAM-ID. CLASSIFICATION.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  FINISH-POS       PIC 9.
       01  DRIVER-NAME      PIC X(6).
       01  TOTAL-CS         PIC 9(9).
       01  BEST-CS          PIC 9(9).
       01  WHOLE-SECONDS    PIC 9(7).
       01  T-MIN            PIC 999.
       01  T-SEC            PIC 99.
       01  T-CS             PIC 99.
       01  B-MIN            PIC 999.
       01  B-SEC            PIC 99.
       01  B-CS             PIC 99.
       PROCEDURE DIVISION.
           ACCEPT FINISH-POS.
           ACCEPT DRIVER-NAME.
           ACCEPT TOTAL-CS.
           ACCEPT BEST-CS.
           DIVIDE TOTAL-CS BY 100 GIVING WHOLE-SECONDS
               REMAINDER T-CS.
           DIVIDE WHOLE-SECONDS BY 60 GIVING T-MIN
               REMAINDER T-SEC.
           DIVIDE BEST-CS BY 100 GIVING WHOLE-SECONDS
               REMAINDER B-CS.
           DIVIDE WHOLE-SECONDS BY 60 GIVING B-MIN
               REMAINDER B-SEC.
           DISPLAY FINISH-POS "  " DRIVER-NAME "  "
               T-MIN ":" T-SEC "." T-CS "  "
               B-MIN ":" B-SEC "." B-CS.
           STOP RUN.
