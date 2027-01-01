<!-- The name of the app. Its "o" is the round sign, and a screen reader says one word. -->
<script lang="ts"></script>

<strong role="img" aria-label="Hobha">H<span class="sign"></span>bha</strong>

<style>
  strong {
    display: inline-flex;
    flex: none;
    align-items: center;
    font-weight: 700;
    letter-spacing: -0.01em;
    line-height: 1;
  }

  /* As large as the word around it, whatever its size. */
  .sign {
    width: 0.86em;
    height: 0.86em;
    margin: 0.12em 0.05em 0;
    background: url('../../../assets/pictures/sign.svg') center / contain no-repeat;
  }
</style>
