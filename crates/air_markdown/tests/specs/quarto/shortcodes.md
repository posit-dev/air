```{r}
before<-1
```

The title is {{< meta title >}} and the version is {{< version >}}.

{{< var release >}} {{< env QUARTO_PROFILE >}} {{< kbd Ctrl-Shift-K >}}

{{< pagebreak >}}

{{< include _abstract.qmd >}}

{{< embed analysis.qmd#fig-results >}}

{{< video https://www.youtube.com/embed/example width="640" >}}

{{< custom key="value with spaces" >}}

```{r}
inside<-c(1,2)
```

```{r}
after<-2
```
