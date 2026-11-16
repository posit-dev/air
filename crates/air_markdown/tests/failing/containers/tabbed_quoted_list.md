<!-- Biome misparses tabs in quoted lists. -->

>	- ````{r setup, echo=FALSE}
>	  x="first
>	      second
>	   third
>	  
>	  	last"
>	  y=2
>	  ````

```r
neighbor=2
```

>	- ````{r setup, echo=FALSE}
>	  x=r"(first
>	      second
>	   third
>	  
>	  	last)"
>	  y=2
>	  ````

```r
neighbor=2
```

>	- ````{r setup, echo=FALSE}
>	  x=r"(first
>	  ```
>	  ~~~
>	  last)"
>	  y=2
>	  ````

```r
neighbor=2
```
